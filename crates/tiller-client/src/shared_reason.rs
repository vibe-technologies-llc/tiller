pub fn shared_reason<Reason: PartialEq>(
    refusals: impl IntoIterator<Item = Option<Reason>>,
) -> Option<Reason> {
    let mut refusals = refusals.into_iter();

    let first = refusals.next()??;
    let mut others = refusals.peekable();

    others.peek()?;
    others
        .all(|other| other.as_ref() == Some(&first))
        .then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHUT_DOWN: Option<&str> = Some("Klipper has shut down");

    #[test]
    fn a_reason_is_shared_when_every_control_is_refused_with_it() {
        assert_eq!(shared_reason([SHUT_DOWN, SHUT_DOWN, SHUT_DOWN]), SHUT_DOWN);
    }

    #[test]
    fn a_control_that_can_be_set_or_has_another_reason_leaves_none_shared() {
        assert_eq!(shared_reason([SHUT_DOWN, None]), None);
        assert_eq!(shared_reason([None, SHUT_DOWN]), None);
        assert_eq!(
            shared_reason([SHUT_DOWN, Some("Too cold"), SHUT_DOWN]),
            None
        );
    }

    #[test]
    fn a_single_control_keeps_its_reason_to_itself() {
        assert_eq!(shared_reason([SHUT_DOWN]), None);
        assert_eq!(shared_reason::<&str>([]), None);
    }
}
