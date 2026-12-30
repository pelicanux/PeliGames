//! The field over the people: it looks for someone in the list and takes the address of a friend.
use super::{members::Member, *};
use peligames_desktop::matrix::{chat::valid_id, is_person};

/// Where an account is when only its name is written.
const SERVER: &str = "matrix.org";

/// The account that was written or pasted, also as a link to it.
pub(super) fn address(written: &str) -> Option<String> {
    let written = written.trim();
    let written = written.strip_prefix("https://matrix.to/#/").unwrap_or(written);
    let written = written.split('?').next()?.replace("%40", "@").replace("%3A", ":");
    let account = written.trim_start_matches('@').to_lowercase();
    let (name, server) = account.split_once(':').unwrap_or((&account, SERVER));
    let letters = |c: char| c.is_ascii_alphanumeric() || "._=-/+".contains(c);
    let user = format!("@{name}:{server}");
    let whole = name.chars().count() > 1 && name.chars().all(letters);
    let place = server.contains('.') && !server.starts_with('.') && !server.ends_with('.');
    (whole && place && valid_id(&user, '@') && is_person(&user)).then_some(user)
}

impl Social {
    pub(super) fn person_field(&self, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        let search = icon_colored("community-add", look.muted).size(look.px(16.));
        look.field("social-find-person", &self.person, cx).child(search)
    }

    /// Whether `member` goes with what was written, which can be nothing.
    pub(super) fn looks_for(&self, member: &Member, cx: &App) -> bool {
        let words = self.person.read(cx).content.trim().to_lowercase();
        let found = |text: &str| text.to_lowercase().contains(&words);
        let whole = || address(&words).is_some_and(|user| user == member.user);
        found(&member.name) || found(&member.user) || whole()
    }

    /// Who is not in the list and can be invited.
    pub(super) fn stranger(&self, me: Option<&str>, cx: &App) -> Option<String> {
        address(&self.person.read(cx).content).filter(|user| Some(user.as_str()) != me)
    }
}

#[cfg(test)]
mod tests {
    use super::address;

    #[test]
    fn an_address_is_read_as_people_write_it() {
        for written in [
            "@ana:matrix.org",
            " ana ",
            "@ana",
            "ana:matrix.org",
            "@Ana:Matrix.org",
            "https://matrix.to/#/@ana:matrix.org",
            "https://matrix.to/#/%40ana%3Amatrix.org?via=matrix.org",
        ] {
            assert_eq!(address(written).as_deref(), Some("@ana:matrix.org"), "{written}");
        }
        assert_eq!(address("@bia:casa.example").as_deref(), Some("@bia:casa.example"));
        for written in ["", "@", "a", "ana maria", "@ana:", "@ana:casa", "joão", "!sala:matrix.org"]
        {
            assert_eq!(address(written), None, "{written}");
        }
    }
}
